// Recipe scaler: nested data with maps of lists, Double formatting, and a companion object with factory methods.
import java.util.TreeMap

data class Ingredient(val name: String, val amount: Double, val unit: String)

class Recipe private constructor(val title: String, private val items: List<Ingredient>) {
    val servings: Int = 4

    fun scale(factor: Double): Recipe =
        Recipe(title, items.map { it.copy(amount = it.amount * factor) })

    fun byUnit(): Map<String, List<String>> {
        val out = TreeMap<String, MutableList<String>>()
        for (i in items) out.getOrPut(i.unit) { mutableListOf() }.add(i.name)
        return out
    }

    fun shopping(): List<String> = items.map { ing ->
        val shown = if (ing.amount % 1.0 == 0.0) ing.amount.toInt().toString()
        else String.format("%.2f", ing.amount)
        "${ing.name} $shown${ing.unit}"
    }

    fun totalWeight(): Double = items.filter { it.unit == "g" }.sumOf { it.amount }

    companion object {
        private val catalog = mapOf(
            "pancake" to listOf(
                Ingredient("flour", 200.0, "g"),
                Ingredient("milk", 0.25, "l"),
                Ingredient("egg", 2.0, "pc"),
                Ingredient("sugar", 15.5, "g"),
            ),
            "soup" to listOf(
                Ingredient("stock", 1.5, "l"),
                Ingredient("carrot", 3.0, "pc"),
            ),
        )

        fun named(name: String): Recipe? = catalog[name]?.let { Recipe(name, it) }

        fun names(): List<String> = catalog.keys.sorted()

        fun scaledTo(name: String, servings: Int): Recipe? =
            named(name)?.scale(servings / 4.0)
    }
}

fun main() {
    println(Recipe.names())
    val base = Recipe.named("pancake") ?: error("missing")
    println(base.shopping())
    println(base.byUnit())
    println("weight=${base.totalWeight()}")

    val doubled = base.scale(2.0)
    println(doubled.shopping())
    println("doubled weight=${doubled.totalWeight()}")

    val soup6 = Recipe.scaledTo("soup", 6)
    println(soup6?.shopping())
    println(Recipe.scaledTo("cake", 2))

    println(String.format("%.3f", 1.0 / 3.0))
    println(String.format("%08.3f|%-8.1f|", 3.14159, -2.5))
    println(1.0e-4)
    println(123456789.0)
    println(0.1 + 0.2)
    println(100.0 / 8)
    println(Math.sqrt(2.0).toFloat())
    println((2.5).rem(1.0))
    println(Math.round(2.5))
    println(Math.round(-2.5))
    println(Math.ceil(-0.5))
    println(7.0.toInt() / 2)
    println(Double.MAX_VALUE > 1e308)
    println(Double.NaN == Double.NaN)
    println(Double.NaN.isNaN())
    println(listOf(3.5, -1.0, 2.25).sorted())
    println(listOf(1.5, 2.5).average())
    println(Recipe.names().map { it.length }.sum().toDouble() / 2)
}
