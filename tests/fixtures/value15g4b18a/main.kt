@JvmInline
value class Name(val value: String)

fun main() {
    val n = Name("x")
    println(n.value)
}
