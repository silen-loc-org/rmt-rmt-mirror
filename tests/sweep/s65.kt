class P(val name: String) { var age = 0; init { age = name.length }; constructor(n: String, a: Int) : this(n) { age = a } }
fun main() { println(P("abc").age); println(P("x", 9).age) }
