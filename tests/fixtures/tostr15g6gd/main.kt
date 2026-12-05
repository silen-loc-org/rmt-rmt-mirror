import java.time.format.DateTimeFormatter

class K(val n: Int) {
    override fun toString(): String = "K$n"
}

fun f(s: String): String = DateTimeFormatter.ISO_DATE.toString() + s

fun g(s: String): String = StringBuilder("b").toString() + s + K(1).toString() + Any().hashCode().toString().length

fun main() {
    println(f("x").length > 0)
    println(g("y"))
}
