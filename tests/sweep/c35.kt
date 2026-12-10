// Turtle graphics on a grid: a value class for headings, a data class position, and a state machine driven by a string script.
@JvmInline
value class Heading(val quarter: Int) {
    fun turnRight(): Heading = Heading((quarter + 1) % 4)
    fun turnLeft(): Heading = Heading((quarter + 3) % 4)
    fun dx(): Int = when (quarter) {
        1 -> 1
        3 -> -1
        else -> 0
    }
    fun dy(): Int = when (quarter) {
        0 -> 1
        2 -> -1
        else -> 0
    }
    override fun toString(): String = listOf("N", "E", "S", "W")[quarter]
}

data class Pos(val x: Int, val y: Int) {
    fun moved(h: Heading, n: Int): Pos = Pos(x + h.dx() * n, y + h.dy() * n)
}

class Turtle(start: Pos, heading: Heading) {
    var pos: Pos = start
        private set
    var heading: Heading = heading
        private set
    private val trail = LinkedHashSet<Pos>().apply { add(start) }
    private var pen = true

    fun run(script: String): Turtle {
        var i = 0
        while (i < script.length) {
            val c = script[i]
            when {
                c == 'F' -> {
                    val n = script.substring(i + 1).takeWhile { it.isDigit() }
                    val steps = if (n.isEmpty()) 1 else n.toInt()
                    repeat(steps) {
                        pos = pos.moved(heading, 1)
                        if (pen) trail.add(pos)
                    }
                    i += n.length
                }
                c == 'R' -> heading = heading.turnRight()
                c == 'L' -> heading = heading.turnLeft()
                c == 'U' -> pen = false
                c == 'D' -> pen = true
                else -> error("unknown op '$c' at $i")
            }
            i++
        }
        return this
    }

    fun trail(): List<Pos> = trail.toList()

    fun bounds(): Pair<Pos, Pos> {
        val xs = trail.map { it.x }
        val ys = trail.map { it.y }
        return Pos(xs.min(), ys.min()) to Pos(xs.max(), ys.max())
    }
}

fun main() {
    val t = Turtle(Pos(0, 0), Heading(0))
    t.run("F2RF3RF2")
    println(t.pos)
    println(t.heading)
    println(t.trail().size)
    println(t.bounds())

    val u = Turtle(Pos(5, 5), Heading(2)).run("UF4DLF2")
    println(u.trail())
    println(u.heading)
    println(u.bounds().second)

    println(runCatching { Turtle(Pos(0, 0), Heading(1)).run("FX") }.exceptionOrNull()?.message)
    var h = Heading(0)
    val seq = mutableListOf<String>()
    repeat(5) {
        seq += h.toString()
        h = h.turnLeft()
    }
    println(seq)
    println(Pos(1, 1).moved(Heading(3), 4))
    println(Pos(0, 0) == Pos(0, 0).moved(Heading(0), 0))
    println(Heading(1).turnRight().turnRight())
    println(t.trail().count { it.x == 0 })
}
