fun t4(out: MutableList<Long>, c: Int) {
    if (c > 0) {
        var v = 0L
        v = v * 10
        out.add(v)
    } else {
        out.clear()
    }
}

fun t5(out: MutableList<Long>, c: Int) {
    when {
        c > 0 -> {
            var v = 0L
            v = v * 10
            out.add(v)
        }
        else -> out.clear()
    }
}

fun main() {
    val out = mutableListOf<Long>()
    t4(out, 1)
    t5(out, 1)
    println(out)
}
