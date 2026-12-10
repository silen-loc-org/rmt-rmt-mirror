// Abstract classes, open and override, super calls, interface properties, varargs, named and default arguments.
interface Identified {
    val id: Int
    val tag: String get() = "id$id"
}

abstract class Vehicle(override val id: Int, val wheels: Int = 4) : Identified {
    abstract fun speed(): Int

    open fun honk(times: Int = 1): String = "beep".repeat(times)

    fun report(): String = "$tag wheels=$wheels speed=${speed()}"
}

open class Car(id: Int, val doors: Int = 4) : Vehicle(id) {
    override fun speed(): Int = 90 + doors

    override fun honk(times: Int): String = "car " + super.honk(times)
}

class Bike(id: Int) : Vehicle(id, wheels = 2) {
    override val tag: String = "bike$id"

    override fun speed(): Int = 25
}

class SportsCar(id: Int) : Car(id, doors = 2) {
    override fun speed(): Int = super.speed() + 60

    override fun honk(times: Int): String = super.honk(times + 1).uppercase()
}

fun total(vararg values: Int): Int {
    var s = 0
    for (v in values) s += v
    return s
}

fun join(sep: String = ", ", vararg parts: String, last: String = "."): String =
    parts.joinToString(sep) + last

fun scale(value: Int, factor: Int = 2, offset: Int = 0): Int = value * factor + offset

class Config {
    lateinit var owner: String

    val cache: Map<String, Int> by lazy {
        println("building cache")
        mapOf("a" to 1, "b" to 2)
    }

    fun ownerOrDefault(): String = if (::owner.isInitialized) owner else "nobody"
}

fun main() {
    val vehicles: List<Vehicle> = listOf(Car(1), Bike(2), SportsCar(3))
    for (v in vehicles) println(v.report())
    for (v in vehicles) println(v.honk())
    println(vehicles[0].honk(times = 3))
    println(vehicles.sumOf { it.speed() })
    println(total())
    println(total(1, 2, 3))
    println(total(*intArrayOf(4, 5)))
    println(join())
    println(join(" | ", "a", "b", last = "!"))
    println(scale(5))
    println(scale(5, offset = 1))
    println(scale(offset = 3, value = 2, factor = 10))
    val cfg = Config()
    println(cfg.ownerOrDefault())
    cfg.owner = "zoe"
    println(cfg.ownerOrDefault())
    println(cfg.cache["b"])
    println(cfg.cache.size)
}
