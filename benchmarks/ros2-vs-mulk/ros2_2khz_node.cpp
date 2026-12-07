// benchmarks/ros2-vs-mulk/ros2_2khz_node.cpp
// Real ROS 2 intra-process C++ 2 kHz (500 us) latency benchmark node.
#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <vector>

#include "rclcpp/rclcpp.hpp"
#include "std_msgs/msg/float64.hpp"

class ControlBenchNode : public rclcpp::Node {
public:
    ControlBenchNode()
        : Node("mulk_ros2_2khz_bench", rclcpp::NodeOptions().use_intra_process_comms(true)) {
        samples_.reserve(2000);
        sub_ = this->create_subscription<std_msgs::msg::Float64>(
            "/torque_cmd", 16,
            [this](std_msgs::msg::Float64::UniquePtr msg) {
                auto now = std::chrono::steady_clock::now().time_since_epoch().count();
                uint64_t lat = static_cast<uint64_t>(now - last_pub_ns_);
                (void)msg;
                samples_.push_back(lat);
                if (samples_.size() >= 2000) {
                    report_and_shutdown();
                }
            });
        pub_ = this->create_publisher<std_msgs::msg::Float64>("/torque_cmd", 16);
        timer_ = this->create_wall_timer(std::chrono::microseconds(500), [this]() {
            auto msg = std::make_unique<std_msgs::msg::Float64>();
            double measured = 0.15;
            double target = 0.50;
            msg->data = std::clamp((target - measured) * 42.0, -40.0, 40.0);
            last_pub_ns_ = std::chrono::steady_clock::now().time_since_epoch().count();
            pub_->publish(std::move(msg));
        });
    }

private:
    void report_and_shutdown() {
        std::sort(samples_.begin(), samples_.end());
        double sum = 0.0;
        for (auto v : samples_) sum += static_cast<double>(v);
        double mean = sum / static_cast<double>(samples_.size());
        double var = 0.0;
        for (auto v : samples_) {
            double d = static_cast<double>(v) - mean;
            var += d * d;
        }
        double sd = std::sqrt(var / static_cast<double>(samples_.size()));
        std::printf(
            "ROS 2 Intra-Process C++ (2 kHz) | P50: %llu ns | P95: %llu ns | P99: %llu ns | Max: %llu ns | Jitter(sd): %.1f ns\n",
            static_cast<unsigned long long>(samples_[samples_.size() / 2]),
            static_cast<unsigned long long>(samples_[static_cast<size_t>(samples_.size() * 0.95)]),
            static_cast<unsigned long long>(samples_[static_cast<size_t>(samples_.size() * 0.99)]),
            static_cast<unsigned long long>(samples_.back()),
            sd);
        rclcpp::shutdown();
    }

    rclcpp::Publisher<std_msgs::msg::Float64>::SharedPtr pub_;
    rclcpp::Subscription<std_msgs::msg::Float64>::SharedPtr sub_;
    rclcpp::TimerBase::SharedPtr timer_;
    int64_t last_pub_ns_ = 0;
    std::vector<uint64_t> samples_;
};

int main(int argc, char** argv) {
    rclcpp::init(argc, argv);
    rclcpp::spin(std::make_shared<ControlBenchNode>());
    rclcpp::shutdown();
    return 0;
}
