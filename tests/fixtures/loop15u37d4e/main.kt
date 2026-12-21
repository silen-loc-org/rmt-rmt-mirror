fun main() {
    for (i in 0..1) {
        class Tick(val n: Int) {
            fun next(): Int = n + 1
        }
        println(Tick(i).next())
    }
    var w = 0
    while (w < 2) {
        class Wt(val n: Int) {
            fun next(): Int = n + 2
        }
        println(Wt(w).next())
        w++
    }
}
