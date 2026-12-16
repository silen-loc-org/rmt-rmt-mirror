fun main() {
    var y: Int? = null
    y = 4
    run { println(y!! + 1) }
    var w: Int? = null
    w = 9
    run { println(w) }
    run { println(w + 2) }
    run { println(w!!) }
}
