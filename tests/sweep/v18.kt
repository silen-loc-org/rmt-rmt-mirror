fun compose(f: (Int) -> Int, g: (Int) -> Int): (Int) -> Int = { x -> f(g(x)) }
fun main() { val h = compose({ it + 1 }, { it * 2 }); println(h(5)) }
