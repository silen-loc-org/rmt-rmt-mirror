class Report(val title: String, rows: List<String>) {
    val total: Int by lazy {
        println("counting $title")
        rows.size * 10
    }

    fun line(): String = "$title:$total"

    companion object {
        const val SEP = "|"

        fun of(title: String): Report = Report(title, listOf("a", "b"))
    }
}

fun main() {
    val r = Report.of("sales")
    println(r.line())
    println(r.line() + Report.SEP)
}
