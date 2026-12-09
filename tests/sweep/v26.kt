fun main() { val m = mutableMapOf("x" to 1); m.merge("x", 5, Int::plus); m.putIfAbsent("y", 2); println(m); println(m.getOrDefault("z", 0)) }
