fun main() { val m = mutableMapOf("a" to 1); m["b"] = 2; m["a"] = m.getValue("a") + 10; println(m.size) }
