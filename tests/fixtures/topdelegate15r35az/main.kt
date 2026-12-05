class Tag(val name: String)

val Tag.upper: String by lazyOf("X" + "Y")

val answer: Int by lazy { 42 }

fun main() {
    val t = Tag("abc")
    println(t.upper)
    println(answer)
}
