class Counter(val count: Int, val label: String?, plain: String) {
    fun show(): String = "$label $count"
    fun next(): Int = count + 1
    fun describe(): String = "n=$count"
}

fun main() {
    println(Counter(3, null, "x").next())
    println(Counter(3, null, "x").describe())
    println(Counter(5, "a", "y").show())
    println(Counter(5, "a", "y").next())
}
