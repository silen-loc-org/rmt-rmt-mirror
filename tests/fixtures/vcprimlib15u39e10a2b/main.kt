// Value classes of the module over a primitive underlying given to `buildList` (`Level(val n: Long)`, a `Long`
// underlying) and to `compareBy` (`Rank(val level: Int)`, an `Int` underlying) (row 15u39e10a2). Derived from kotlinc
// output: the `Level`s are boxed by `box-impl` into the builder, the `compareBy` selector reads the `int` of `Rank`.
@JvmInline
value class Level(val n: Long)

@JvmInline
value class Rank(val level: Int)

fun levels(upTo: Long): List<Level> = buildList {
    var i = 1L
    while (i <= upTo) {
        add(Level(i * i))
        i *= 2
    }
}

fun main() {
    println(levels(20L))
    val ranks = listOf(Rank(5), Rank(-1), Rank(0))
    println(ranks.sortedWith(compareBy { it.level }).map { it.level })
    println(ranks.sortedBy { -it.level })
}
