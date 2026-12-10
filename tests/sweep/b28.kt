// Nested object and companion object with const vals, a factory with a private constructor, and an interface on the companion.
class Temperature private constructor(val celsius: Double) {
    companion object Factory : Scale {
        const val ABSOLUTE_ZERO = -273.15
        private const val TAG = "temp"
        var created: Int = 0
            private set

        fun ofCelsius(c: Double): Temperature? {
            if (c < ABSOLUTE_ZERO) return null
            created++
            return Temperature(c)
        }

        fun ofFahrenheit(f: Double): Temperature? = ofCelsius((f - 32) * 5 / 9)

        override fun label(): String = TAG

        object Limits {
            const val MAX = 1000.0
            val range: ClosedFloatingPointRange<Double> = ABSOLUTE_ZERO..MAX
        }
    }

    val fahrenheit: Double get() = celsius * 9 / 5 + 32

    fun kelvin(): Double = celsius - ABSOLUTE_ZERO

    override fun toString(): String = "%.1fC".format(celsius)
}

interface Scale {
    fun label(): String
}

object Units {
    const val SEPARATOR = " | "
    val names: List<String> = listOf("C", "F", "K")

    object Nested {
        fun describe(): String = names.joinToString(SEPARATOR)
    }
}

class Thermo(val name: String) {
    companion object {
        var instances = 0
    }

    init {
        instances++
    }
}

fun main() {
    val boiling = Temperature.ofCelsius(100.0)
    println(boiling)
    println(boiling?.fahrenheit)
    println(boiling?.kelvin())
    println(Temperature.ofCelsius(-300.0))
    println(Temperature.ofFahrenheit(212.0))
    println(Temperature.created)
    println(Temperature.label())
    println(Temperature.Factory.label())
    println(Temperature.Factory.Limits.MAX)
    println(Temperature.Factory.Limits.range.contains(-10.0))
    println(Temperature.ABSOLUTE_ZERO)
    println(Units.Nested.describe())
    println(Units.SEPARATOR.trim().length)

    Thermo("a")
    Thermo("b")
    println(Thermo.instances)
    val scale: Scale = Temperature
    println(scale.label())
    val temps = listOf(0.0, 37.0, -1000.0).mapNotNull { Temperature.ofCelsius(it) }
    println(temps)
    println(temps.map { "%.2f".format(it.kelvin()) })
    println(Temperature.created)
}
