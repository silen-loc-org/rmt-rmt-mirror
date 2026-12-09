fun main() { val m = mutableMapOf<String, MutableList<Int>>(); m.getOrPut("a") { mutableListOf() }.add(1); m.getOrPut("a") { mutableListOf() }.add(2); println(m) }
