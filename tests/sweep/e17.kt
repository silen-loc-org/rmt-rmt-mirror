// A report builder: default and named arguments, vararg of values, top-level and member const vals,
// a builder with a lambda receiver, function types as parameters, and string padding for columns.
const val COLUMN_WIDTH = 8
const val SEPARATOR = "|"

class Report(val title: String) {
    private val rows = mutableListOf<List<String>>()
    private val notes = ArrayList<String>()

    companion object {
        const val MAX_ROWS = 6
        fun untitled(): Report = Report("untitled")
    }

    fun row(vararg cells: Any?, align: Char = 'l') {
        if (rows.size >= MAX_ROWS) {
            notes.add("dropped ${cells.size} cells")
            return
        }
        rows.add(cells.map { cell -> if (align == 'r') cell.toString().padStart(COLUMN_WIDTH) else cell.toString().padEnd(COLUMN_WIDTH) })
    }

    fun note(text: String, prefix: String = "note: ", suffix: String = "") {
        notes.add(prefix + text + suffix)
    }

    fun render(width: Int = COLUMN_WIDTH, footer: Boolean = true, transform: (String) -> String = { it }): String {
        val sb = StringBuilder()
        sb.append(title.uppercase().padEnd(width)).append('\n')
        for (r in rows) {
            sb.append(r.joinToString(SEPARATOR) { transform(it) }).append('\n')
        }
        if (footer) sb.append("rows=${rows.size} notes=${notes.size}").append('\n')
        return sb.toString()
    }

    fun notesList(): List<String> = notes.toList()
}

fun build(block: Report.() -> Unit): Report = Report("sales").apply(block)

fun sumAll(vararg xs: Int, start: Int = 0): Int {
    var total = start
    for (x in xs) total += x
    return total
}

fun main() {
    val report = build {
        row("item", "qty", "price")
        row("pen", 3, 1.5, align = 'r')
        row("ink", 10, 0.25)
        row("pad", sumAll(1, 2, 3), 2.0f, align = 'r')
        note("prices in EUR")
        note("rounded", suffix = "!")
        note(prefix = "warn: ", text = "stale")
        row("cup", null, 'x')
        row("tea")
        row("bag", 1, 2)
        row("box", 4, 5)
    }
    print(report.render())
    print(report.render(width = 12, footer = false))
    print(report.render(transform = { it.uppercase() }))
    println(report.notesList())
    println(sumAll())
    println(sumAll(4, 5, start = 100))
    println(sumAll(*intArrayOf(7, 8, 9)))
    println(Report.untitled().render(footer = false))
    println(Report.MAX_ROWS * COLUMN_WIDTH)
    println("$SEPARATOR$COLUMN_WIDTH$SEPARATOR")
}
