class Tag(val label: String) {
    companion object {
        const val PREFIX = "tag"
        const val WIDTH = 4
        const val MARK = '#'
        const val ON = true
        const val SCALE = 2.5
    }

    fun show(n: Int): String = "$label/$n/${PREFIX}/${WIDTH * 2}/$MARK"

    fun pair(): String = label + MARK + ON + SCALE + WIDTH
}

object Units {
    const val SUFFIX = "kg"
    const val COUNT = 3L
}

const val GLOBAL = 11

fun main() {
    val t = Tag("box")
    println(t.show(7))
    println(t.pair())
    println("w=${Tag.WIDTH} s=${Tag.SCALE} o=${Units.SUFFIX} c=${Units.COUNT} g=$GLOBAL")
    println("${Units.COUNT}${GLOBAL}" + Units.SUFFIX + Tag.MARK)
    println(Tag.PREFIX + Tag.MARK + Tag.WIDTH + Units.SUFFIX)
    val n = 5
    println("n=$n " + Tag.PREFIX + " " + GLOBAL)
}
