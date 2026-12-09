fun <T : Comparable<T>> maxOf3(a: T, b: T, c: T): T = maxOf(a, maxOf(b, c))
fun main() { println(maxOf3(1, 5, 3)); println(maxOf3("a", "c", "b")) }
