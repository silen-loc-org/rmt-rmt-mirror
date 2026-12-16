// runningFold (inline stdlib with apply and an early return), forEach inside a lambda with receiver nested in a builder.
class Report {
    private val lines = mutableListOf<String>()

    fun line(s: String) {
        lines.add(s)
    }

    fun section(title: String, body: Report.() -> Unit) {
        lines.add("== $title ==")
        body()
    }

    fun text(): String = lines.joinToString("\n")
}

fun report(build: Report.() -> Unit): String = Report().apply(build).text()

fun main() {
    val items = listOf("pen", "desk", "cup")
    println(listOf(1, 2, 3, 4).runningFold(0) { acc, x -> acc + x })
    println(emptyList<Int>().runningFold(7) { acc, x -> acc + x })
    val text = report {
        line("start")
        section("items") {
            items.forEach { line("$it: ${it.length}") }
        }
        line("end")
    }
    println(text)
}
