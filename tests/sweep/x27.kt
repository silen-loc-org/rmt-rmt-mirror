fun main() { val s = buildList { add(1); addAll(listOf(2, 3)); add(4) }; println(s); val m = buildMap { put("a", 1); put("b", 2) }; println(m) }
