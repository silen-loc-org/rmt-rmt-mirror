fun main() { val nums = mutableListOf(5, 3, 8); nums.add(1, 7); nums.removeIf { it > 6 }; println(nums); nums.clear(); println(nums.isEmpty()) }
