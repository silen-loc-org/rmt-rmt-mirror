fun apply2(f: (Int) -> Int, x: Int) = f(f(x))
fun main() { println(apply2({ it + 3 }, 1)); println(apply2(Int::inc, 1)) }
