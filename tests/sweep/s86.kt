class Adder(val k: Int) { operator fun invoke(x: Int) = x + k }
fun main() { val a = Adder(5); println(a(10)) }
