class Box(val size: Int) {
    val label: String get() = "box:$size"
    val doubled: Int get() = size * 2

    fun describe(): String = label + doubled
}

fun main() {
    val b = Box(3)
    println(b.label)
    println(b.doubled)
    println(b.describe())
}
