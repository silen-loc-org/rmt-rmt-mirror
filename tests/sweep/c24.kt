// Inventory of tools: an open class hierarchy with protected state, super calls, and an overridden toString in each level.
open class Tool(protected val label: String, val weight: Int) {
    protected var uses = 0

    open fun use(): String {
        uses++
        return "using $label"
    }

    open fun summary(): String = "$label(w=$weight, uses=$uses)"

    override fun toString(): String = summary()
}

open class PoweredTool(label: String, weight: Int, private val watts: Int) : Tool(label, weight) {
    private var charge = 100

    override fun use(): String {
        charge -= watts / 10
        return super.use() + " on ${charge}%"
    }

    override fun summary(): String = super.summary() + "[${watts}W]"

    fun recharge(): PoweredTool {
        charge = 100
        return this
    }
}

class Drill(name: String, watts: Int) : PoweredTool(name, 3, watts) {
    private var bit = "std"

    fun swapBit(b: String): Drill {
        bit = b
        return this
    }

    override fun use(): String = super.use() + " with $bit bit"

    override fun summary(): String = "drill:" + super.summary()
}

class Hammer : Tool("hammer", 2) {
    override fun use(): String {
        val base = super.use()
        return "$base, hit!"
    }
}

class Shelf(private val tools: MutableList<Tool>) {
    fun add(t: Tool): Shelf {
        tools += t
        return this
    }

    fun heaviest(): Tool? = tools.maxByOrNull { it.weight }

    fun useAll(): List<String> = tools.map { it.use() }

    fun report(): String = tools.joinToString(separator = " | ") { it.summary() }
}

fun main() {
    val shelf = Shelf(mutableListOf())
    shelf.add(Hammer()).add(Drill("drill", 500)).add(Tool("saw", 4)).add(PoweredTool("sander", 1, 240))
    println(shelf.useAll())
    println(shelf.report())
    println(shelf.heaviest())

    val d = Drill("auger", 900).swapBit("spade")
    println(d.use())
    println(d.use())
    println(d.summary())
    println(d)
    println(d.recharge().use())

    val t: Tool = d
    println(t is PoweredTool)
    println(t.weight + t.hashCode() * 0)
    println(t.use().length)

    val tools = listOf<Tool>(Hammer(), Tool("nail", 0))
    println(tools.map { it.summary() })
    println(tools.sumOf { it.weight })
    val powered = tools.filterIsInstance<PoweredTool>()
    println(powered.size)
    println(Hammer().also { it.use() }.summary())
    println(PoweredTool("lamp", 1, 5).recharge().use())
}
