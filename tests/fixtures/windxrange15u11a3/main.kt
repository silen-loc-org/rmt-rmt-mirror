fun main() {
    for ((i, v) in (3..5).withIndex()) {
        println("$i $v")
    }
    for ((i, v) in (3 until 6).withIndex()) {
        println("$i $v")
    }
}
