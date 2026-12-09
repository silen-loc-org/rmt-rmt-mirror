// Nested objects: an object with a var and a list, an object nested in an object, a class-nested object with a var,
// lambdas that mutate the object's state.
object Clock {
    var ticks: Int = 0
    val history = mutableListOf<Int>()

    fun tick(by: Int = 1): Int {
        ticks += by
        history.add(ticks)
        return ticks
    }

    object Inner {
        var label = "inner"
        fun mark(): String {
            Clock.tick(5)
            return "$label ${Clock.ticks}"
        }
    }
}

class Stage {
    object Limits {
        var max: Long = 10L
        const val MIN = 2
    }

    private var stageCount = 0L

    fun run(xs: List<Long>): Long {
        xs.forEach { x ->
            if (x <= Limits.max) stageCount += x
        }
        return stageCount
    }
}

fun main() {
    Clock.tick()
    Clock.tick(3)
    println(Clock.ticks)
    println(Clock.Inner.mark())
    println(Clock.history)
    val step = { Clock.tick(2) }
    repeat(2) { step() }
    println(Clock.ticks)
    val s = Stage()
    println(s.run(listOf(1L, 20L, 4L)))
    Stage.Limits.max = 3L
    println(s.run(listOf(2L, 5L)))
    println(Stage.Limits.MIN + 1)
}
