import kotlin.time.Duration

fun describe(d: Duration?): String = d.toString()

fun label(n: Int?): String {
    val s = n.toString()
    return s + "!"
}

fun local(text: String): String {
    val d: Duration? = if (text.isEmpty()) null else Duration.parse(text)
    return d.toString()
}



fun main() {
    println(describe(Duration.parse("3s")))
    println(describe(null))
    println(label(4))
    println(label(null))
    println(local("2m"))
    println(local(""))
}
