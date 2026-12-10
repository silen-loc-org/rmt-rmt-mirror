// Nested and inner classes, an anonymous object, a local class, and a small state machine.
class Machine(private val name: String) {
    enum class State { IDLE, RUNNING, DONE }

    inner class Run(var left: Int) {
        var state: State = State.IDLE

        fun step(): Boolean {
            if (state == State.DONE) return false
            left -= 1
            state = if (left <= 0) State.DONE else State.RUNNING
            return state != State.DONE
        }

        override fun toString(): String = "$name/left=$left/$state"
    }

    class Stats(val total: Int, val failed: Int) {
        val rate: Double get() = if (total == 0) 0.0 else failed.toDouble() / total
    }

    fun start(steps: Int): Run = Run(steps)
}

fun countDown(from: Int): List<Int> {
    class Tick(val n: Int) {
        fun next(): Tick = Tick(n - 1)

        val value: Int get() = n * 10
    }

    val out = mutableListOf<Int>()
    var t = Tick(from)
    while (t.n > 0) {
        out.add(t.value)
        t = t.next()
    }
    return out
}

fun makeCounter(): () -> Int {
    var c = 0
    return object : () -> Int {
        override fun invoke(): Int {
            c += 1
            return c
        }
    }
}

interface Visitor<R> {
    fun visitLeaf(v: Int): R
    fun visitNode(children: List<R>): R
}

sealed class Tree {
    data class Leaf(val v: Int) : Tree()
    data class Node(val kids: List<Tree>) : Tree()
}

fun <R> Tree.accept(vis: Visitor<R>): R = when (this) {
    is Tree.Leaf -> vis.visitLeaf(v)
    is Tree.Node -> vis.visitNode(kids.map { it.accept(vis) })
}

fun main() {
    val m = Machine("alpha")
    val run = m.start(3)
    println(run)
    while (run.step()) println(run)
    println(run)
    println(m.start(1).also { it.step() })
    val st = Machine.Stats(8, 2)
    println(st.rate)
    println(countDown(4))
    val next = makeCounter()
    println(next() + next() + next())
    val sumVisitor = object : Visitor<Int> {
        override fun visitLeaf(v: Int): Int = v

        override fun visitNode(children: List<Int>): Int = children.sum()
    }
    val depthVisitor = object : Visitor<String> {
        override fun visitLeaf(v: Int): String = "$v"

        override fun visitNode(children: List<String>): String = children.joinToString(",", "(", ")")
    }
    val tree = Tree.Node(listOf(Tree.Leaf(1), Tree.Node(listOf(Tree.Leaf(2), Tree.Leaf(3))), Tree.Leaf(4)))
    println(tree.accept(sumVisitor))
    println(tree.accept(depthVisitor))
    println(Machine.State.valueOf("DONE").ordinal)
}
