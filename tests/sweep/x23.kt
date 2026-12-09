enum class Op { ADD { override fun apply(a: Int, b: Int) = a + b }, MUL { override fun apply(a: Int, b: Int) = a * b }; abstract fun apply(a: Int, b: Int): Int }
fun main() { for (o in Op.entries) println("$o ${o.apply(3, 4)}") }
