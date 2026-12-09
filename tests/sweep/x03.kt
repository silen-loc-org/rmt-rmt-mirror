class Adder(val k: Int) { operator fun invoke(x: Int) = x + k }
fun main() { val add5 = Adder(5); println(add5(10)); println(listOf(1, 2).map { add5(it) }) }
