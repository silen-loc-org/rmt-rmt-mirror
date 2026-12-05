fun make(tag: String): String.(Int) -> String = { n -> this + tag + n }

fun apply(text: String, f: String.(Int) -> String): String = text.f(2)

fun main() {
    val f = make("!")
    println("a".f(1))
    println(apply("b") { n -> this + n })
}
