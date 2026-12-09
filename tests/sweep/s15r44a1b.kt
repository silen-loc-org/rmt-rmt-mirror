object Tally {
    var total = 10L
    fun up(): Long = total++
    fun down() { --total }
    fun twice() { total += 2 }
}
class Box {
    private var hidden = 0
        set(v) { field = v * 1 }
    fun bump(): Int = ++hidden
}
fun main() {
    println(Tally.up()); Tally.down(); Tally.twice(); println(Tally.total)
    println(Box().bump())
}
