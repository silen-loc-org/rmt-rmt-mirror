fun <T : Comparable<T>> maxOf3(a: T, b: T, c: T): T = maxOf(a, maxOf(b, c))
fun main() { println(maxOf3(3, 9, 4)); println(maxOf3("b", "a", "c")) }
