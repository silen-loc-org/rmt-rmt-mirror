object IdGen {
    private var next = 100
    val issued = mutableListOf<Int>()
    fun issue(): Int {
        val id = next++
        issued.add(id)
        return id
    }
}

class Temperature private constructor(val kelvin: Double) {
    val celsius: Double get() = kelvin - 273.15

    companion object {
        const val ABS_ZERO = 0.0
        fun fromCelsius(c: Double): Temperature = Temperature(c + 273.15)
        fun fromKelvin(k: Double): Temperature {
            require(k >= ABS_ZERO) { "below absolute zero: $k" }
            return Temperature(k)
        }
        private var made = 0
        fun made(): Int = made
    }

    init {
        made++
    }

    override fun toString(): String = "%.2fC".format(celsius)
}

enum class Op(val symbol: String) {
    ADD("+") {
        override fun apply(a: Int, b: Int): Int = a + b
    },
    SUB("-") {
        override fun apply(a: Int, b: Int): Int = a - b
    },
    MUL("*") {
        override fun apply(a: Int, b: Int): Int = a * b
    },
    DIV("/") {
        override fun apply(a: Int, b: Int): Int = if (b == 0) throw ArithmeticException("div by zero") else a / b
    };

    abstract fun apply(a: Int, b: Int): Int

    fun applyLong(a: Long, b: Long): Long = when (this) {
        ADD -> a + b
        SUB -> a - b
        MUL -> a * b
        DIV -> a / b
    }
}

enum class Level { LOW, MEDIUM, HIGH;
    fun next(): Level = entries[(ordinal + 1) % entries.size]
}

object Config {
    val defaults: Map<String, String> = mapOf("mode" to "fast", "depth" to "3")
    fun get(key: String): String = overrides[key] ?: defaults[key] ?: "?"
    private val overrides = HashMap<String, String>()
    fun set(key: String, value: String) {
        overrides[key] = value
    }
}

fun main() {
    val ids = List(3) { IdGen.issue() }
    println(ids)
    println(IdGen.issued.sum())

    val t1 = Temperature.fromCelsius(25.0)
    val t2 = Temperature.fromKelvin(0.0)
    println(t1)
    println(t2)
    println(Temperature.made())
    try {
        Temperature.fromKelvin(-5.0)
    } catch (e: IllegalArgumentException) {
        println("caught: ${e.message}")
    }
    println(Temperature.ABS_ZERO)

    for (op in Op.entries) {
        println("${op.name} ${op.symbol} ${op.apply(12, 4)} ${op.applyLong(7L, 3L)}")
    }
    println(Op.valueOf("MUL").ordinal)
    println(Op.entries.map { it.symbol }.joinToString(" "))
    try {
        Op.DIV.apply(1, 0)
    } catch (e: ArithmeticException) {
        println("arith: ${e.message}")
    }
    println(Op.ADD.javaClass == Op.SUB.javaClass)

    var lvl = Level.LOW
    repeat(4) {
        print(lvl.name.lowercase() + " ")
        lvl = lvl.next()
    }
    println()
    println(Level.entries.indexOf(Level.HIGH))
    val byLevel = Level.entries.associateWith { it.name.length }
    println(byLevel)
    when (lvl) {
        Level.LOW -> println("low now")
        Level.MEDIUM, Level.HIGH -> println("not low")
    }

    println(Config.get("mode"))
    Config.set("mode", "slow")
    println(Config.get("mode") + "/" + Config.get("depth") + "/" + Config.get("x"))
    println(Config === Config)
}
