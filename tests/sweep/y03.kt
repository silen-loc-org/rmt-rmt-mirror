// Enum with constructor properties, abstract members, and entry bodies.
enum class Planet(val massKg: Double, val radiusM: Double) {
    MERCURY(3.303e+23, 2.4397e6) {
        override fun surface() = "rocky"
    },
    EARTH(5.976e+24, 6.37814e6) {
        override fun surface() = "water and land"
        override fun greeting() = "hello from home"
    },
    JUPITER(1.9e+27, 7.1492e7) {
        override fun surface() = "gas"
    };

    abstract fun surface(): String
    open fun greeting(): String = "hi from ${name.lowercase()}"

    val gravity: Double get() = 6.67300E-11 * massKg / (radiusM * radiusM)
}

enum class Level { LOW, MEDIUM, HIGH }

fun main() {
    for (p in Planet.values()) {
        println("${p.name} ${p.ordinal} ${p.surface()} ${p.greeting()}")
        println("  gravity %.2f".format(p.gravity))
    }
    println(Planet.valueOf("EARTH").massKg)
    println(Planet.EARTH.javaClass == Planet.MERCURY.javaClass)
    println(Planet.EARTH.declaringJavaClass.simpleName)
    println(Planet.entries.filter { it.radiusM > 1e7 })
    println(Level.entries.map { it.name.first() })
    println(Level.valueOf("HIGH").compareTo(Level.LOW))
    try {
        Level.valueOf("EXTREME")
    } catch (e: IllegalArgumentException) {
        println("caught: ${e.message}")
    }
    val byLevel = Level.entries.associateWith { it.ordinal * 10 }
    println(byLevel)
    val next = Level.entries.getOrNull(Level.HIGH.ordinal + 1)
    println(next)
    println(Planet.JUPITER.surface().length + Level.MEDIUM.name.length)
}
