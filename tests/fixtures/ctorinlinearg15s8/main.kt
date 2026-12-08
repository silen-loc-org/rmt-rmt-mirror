data class Weighted<T>(val range: T, val priority: Double)

data class PriorityList<T>(val ranges: List<Weighted<T>>)

fun <T> PriorityList(vararg values: Weighted<T>): PriorityList<T> =
    PriorityList(values.toList().sortedByDescending { it.priority })

class Box(val values: List<Int>)

fun box(values: List<Int>): Box = Box(values.sortedBy { -it })

fun box2(values: List<Int>): Box =
    Box(values.sortedBy { -it })

fun box3(values: List<Int>): Box = Box(values.toList().sortedBy { -it })

fun main() {
    println(PriorityList(Weighted("a", 0.5), Weighted("b", 0.9)))
    println(box(listOf(1, 3, 2)).values)
}

fun box4(values: List<Int>): Box = Box(values.sortedBy { it.toString() })

fun box5(values: List<Int>): Box = Box(values.sortedByDescending { -it })
