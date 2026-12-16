fun main() {
    for ((i, v) in (1..9 step 3).withIndex()) {
        println("$i $v")
    }
    for ((i, v) in (9 downTo 1 step 2).withIndex()) {
        println("$i $v")
    }
}
