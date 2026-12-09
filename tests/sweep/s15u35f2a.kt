// Suspend lambdas of `sequence { yield(<Int constant>) }` (row 15u35f2a): top-level, one yield, member, local.
fun constants(): Sequence<Int> = sequence {
    yield(-5)
    yield(127)
    yield(70000)
}

fun single(): Sequence<Int> = sequence {
    yield(1)
}

class Holder {
    fun member(): Sequence<Int> = sequence {
        yield(3)
        yield(4)
    }
}

fun local(): List<Int> {
    fun inner(): Sequence<Int> = sequence {
        yield(5)
        yield(6)
    }
    return inner().toList()
}

fun main() {
    println(constants().take(5).toList())
    println(single().toList())
    println(Holder().member().toList())
    println(local())
    println(constants().first() + single().first())
}
