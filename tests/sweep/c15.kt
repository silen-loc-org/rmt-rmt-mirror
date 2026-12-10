// Elevator simulation: enum with abstract members and valueOf, a state holder with require/check, and a repeat loop.
enum class Dir(val step: Int) {
    UP(1) {
        override fun reverse(): Dir = DOWN
    },
    DOWN(-1) {
        override fun reverse(): Dir = UP
    },
    IDLE(0) {
        override fun reverse(): Dir = IDLE
    };

    abstract fun reverse(): Dir
}

class Elevator(val floors: Int, start: Int) {
    var floor: Int = start
        private set
    var dir: Dir = Dir.IDLE
        private set
    private val requests = sortedSetOf<Int>()
    private val visited = mutableListOf<Int>()

    init {
        require(start in 0 until floors) { "start $start outside 0..${floors - 1}" }
        visited.add(start)
    }

    fun request(f: Int) {
        check(f in 0 until floors) { "no floor $f" }
        if (f != floor) requests += f
    }

    fun step(): Boolean {
        if (requests.isEmpty()) {
            dir = Dir.IDLE
            return false
        }
        if (dir == Dir.IDLE) dir = if (requests.first() > floor) Dir.UP else Dir.DOWN
        val ahead = requests.filter { (it - floor) * dir.step > 0 }
        if (ahead.isEmpty()) dir = dir.reverse()
        val target = requests.filter { (it - floor) * dir.step >= 0 }.minByOrNull { Math.abs(it - floor) }
            ?: requests.first()
        floor += dir.step
        visited.add(floor)
        requests.remove(floor)
        if (floor == target) requests.remove(target)
        return true
    }

    fun history(): List<Int> = visited.toList()
}

fun parseDir(s: String): Dir? = try {
    Dir.valueOf(s.uppercase())
} catch (e: IllegalArgumentException) {
    null
}

fun main() {
    println(Dir.valueOf("UP").step)
    println(Dir.entries.map { it.reverse() })
    println(parseDir("down"))
    println(parseDir("sideways"))
    println(Dir.values().map { it.name.lowercase() })
    println(Dir.UP.compareTo(Dir.IDLE))
    println(Dir.DOWN.ordinal + Dir.IDLE.ordinal)

    val e = Elevator(6, 0)
    e.request(3)
    e.request(1)
    e.request(0)
    e.request(4)
    println("pending start: dir=${e.dir}")
    var moves = 0
    repeat(12) {
        if (e.step()) moves++
    }
    println("moves=$moves floor=${e.floor} dir=${e.dir}")
    println(e.history())

    val bad = runCatching { Elevator(3, 5) }
    println(bad.exceptionOrNull()?.message)
    println(runCatching { e.request(9) }.exceptionOrNull()?.message)

    val groups = e.history().groupingBy { it }.eachCount()
    println(groups.toSortedMap())
    val busiest = groups.maxByOrNull { it.value }?.key
    println("busiest=$busiest")
    println(e.history().windowed(2).count { (a, b) -> a == b })
    println(e.history().zipWithNext { a, b -> b - a }.sum())
    println(Dir.UP.name + "/" + Dir.DOWN.reverse().name)
}
