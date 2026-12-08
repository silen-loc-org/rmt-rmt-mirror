class Box(val n: Int)

object Stats {
    val timings = 2
    val label = "stats"
    val box = Box(4)
    private val secret = 7
    const val LIMIT = 9
    private const val STEP = 5
    var count = 3
    var name = "n"
    private var hidden = 1

    fun total(): Int = timings + secret + LIMIT + box.n + Stats.timings + this.timings + Stats.secret

    fun describe(): String = label + total()

    fun bump() {
        count = count + 1
        Stats.count = count + 2
        this.name = "m"
        hidden = hidden + STEP
    }

    fun later(): () -> Int = { timings + secret + LIMIT + STEP + box.n }

    fun nested(): () -> () -> String = { { label + name + hidden } }

    fun store(): () -> Unit = { count = timings; name = label; hidden = secret }
}

fun main() {
    println(Stats.timings)
    println(Stats.label)
    println(Stats.box.n)
    println(Stats.LIMIT)
    println(Stats.describe())
    println(Stats.later()())
    Stats.bump()
    Stats.count = 10
    Stats.name = "z"
    println(Stats.nested()()())
    Stats.store()()
    println(Stats.count)
}
