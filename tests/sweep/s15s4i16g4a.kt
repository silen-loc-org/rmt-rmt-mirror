fun main() {
    val h: (Int, Int) -> Int = Int::plus
    val t: (Int, Int) -> Int = Int::times
    val c: (Int, Int) -> Int = Int::compareTo
    println(h(1, 2))
    println(t(3, 4))
    println(c(3, 4))
    val l: (Long, Long) -> Long = Long::plus
    val d: (Double, Double) -> Double = Double::minus
    println(l(1L, 2L))
    println(d(5.0, 1.5))
    val s: (String, Any?) -> String = String::plus
    val x: Any? = 1
    println(s("a", x))
}
