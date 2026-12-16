fun main() {
    for ((i, v) in (3..5).withIndex()) {
        println("$i $v")
    }
    for ((i, v) in (3 until 6).withIndex()) {
        if (v == 4) continue
        println("until $i $v")
    }
    for ((i, v) in (5 downTo 3).withIndex()) {
        if (i == 2) break
        println("down $i $v")
    }
}
