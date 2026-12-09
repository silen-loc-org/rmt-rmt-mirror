fun f(i: Int, a: Any): Boolean = i.equals(a)
fun g(i: Int, a: Int): Boolean = i.equals(a)
fun h(i: Long): Boolean = i.equals(3L)
fun k(i: Int, a: Any): Boolean { val r = i.equals(a); return r }
fun main() { println(f(3, 3)); println(g(1, 2)); println(h(2L)); println(k(1, 1)) }
