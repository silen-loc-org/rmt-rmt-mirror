fun main() { val xs = listOf(3, 1, 2); println(xs.any { it > 2 }); println(xs.all { it > 0 }); println(xs.count { it % 2 == 1 }); println(xs.indexOf(2)); println(xs.contains(5)) }
