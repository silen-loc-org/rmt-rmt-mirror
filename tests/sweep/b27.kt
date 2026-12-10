// Template-method pattern: an abstract report class with protected open hooks and a concrete subclass each.
abstract class Report(protected val title: String) {
    protected open val separator: String = "-"

    protected abstract fun rows(): List<Pair<String, Int>>

    protected open fun header(): String = "== $title =="

    protected open fun footer(total: Int): String = "total: $total"

    fun render(): String {
        val data = rows()
        val lines = ArrayList<String>()
        lines.add(header())
        for ((name, value) in data) {
            lines.add("$name$separator$value")
        }
        lines.add(footer(data.sumOf { it.second }))
        return lines.joinToString("\n")
    }
}

class SalesReport(private val regions: Map<String, List<Int>>) : Report("Sales") {
    override val separator: String = ": "

    override fun rows(): List<Pair<String, Int>> =
        regions.map { (name, months) -> name to months.sum() }.sortedBy { it.first }

    override fun footer(total: Int): String = super.footer(total) + " (${rows().size} regions)"
}

class CountReport(private val words: List<String>) : Report("Counts") {
    override fun rows(): List<Pair<String, Int>> =
        words.groupingBy { it }.eachCount().entries
            .sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
            .map { it.key to it.value }

    override fun header(): String = "#" + super.header()
}

class EmptyReport : Report("Nothing") {
    override fun rows(): List<Pair<String, Int>> = emptyList()
}

open class Greeting(protected open val who: String) {
    fun say(): String = "hi " + who
}

class LoudGreeting(override val who: String) : Greeting(who.uppercase()) {
    fun both(): String = "${say()} / ${who}"
}

fun main() {
    val sales = SalesReport(mapOf("west" to listOf(10, 20), "east" to listOf(5), "north" to listOf(7, 7, 7)))
    println(sales.render())
    println()
    val counts = CountReport("the cat and the hat and the bat".split(" "))
    println(counts.render())
    println()
    println(EmptyReport().render())

    val reports: List<Report> = listOf(sales, counts, EmptyReport())
    println(reports.map { it.render().lines().size })
    println(LoudGreeting("ann").say())
    println(LoudGreeting("ben").both())
    println(Greeting("cy").say().length)
}
