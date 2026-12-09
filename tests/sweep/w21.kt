fun main() { val m = mutableMapOf<String, MutableList<Int>>(); for (i in 1..6) m.getOrPut(if (i % 2 == 0) "even" else "odd") { mutableListOf() }.add(i); println(m) }
