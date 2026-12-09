enum class Planet(val mass: Double) { MERCURY(3.3), EARTH(5.9); fun heavy() = mass > 4 }
fun main() { for (p in Planet.entries) println("${p.name} ${p.heavy()}") }
