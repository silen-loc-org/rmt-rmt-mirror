@JvmInline
value class Name(val value: String)

fun show(n: Name): String = n.value

fun make(s: String): Name = Name(s)

fun main() {
    println(show(make("x")))
}
