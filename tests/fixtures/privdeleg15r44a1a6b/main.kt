import kotlin.properties.Delegates

class RuleSet(val n: Int) {
    private val index: Map<String, Int> by lazy {
        println("building index")
        mapOf("a" to n)
    }
    private val size: Int by lazy { 3 }
    private val label: String by lazy { "set$n" }

    fun position(name: String): Int? = index[name]
    fun twice(): Int = size * 2
    fun later(): () -> Int = { size + 1 }
    fun viaLambda(): Int {
        val f = { index.size }
        return f()
    }
    fun text(): String = "$label/$size"

    inner class View {
        fun show(): Int = size + 1
    }

    class Nested {
        fun peek(r: RuleSet): Int = r.size
    }

    fun view(): Int = View().show()
}

class Holder {
    private var count: Int by Delegates.observable(0) { p, old, new -> println("${p.name} $old -> $new") }
    fun bump(): Int {
        count = count + 2
        return count
    }
}

class Store(data: Map<String, Int>) {
    private val table: Int by mapOf("k" to 7)
    fun read(): Int = table + 1
}

fun main() {
    val r = RuleSet(4)
    println(r.position("a"))
    println(r.twice())
    println(r.later()())
    println(r.viaLambda())
    println(r.text())
    println(r.view())
    println(RuleSet.Nested().peek(RuleSet(1)))
    println(Holder().bump())
    println(Store(emptyMap()).read())
}
