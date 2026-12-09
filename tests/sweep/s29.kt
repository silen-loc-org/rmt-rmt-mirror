fun main() { val f: (Int) -> Int = { it * 3 }; val g = { a: Int, b: Int -> a - b }; println(f(4) + g(10, 3)) }
