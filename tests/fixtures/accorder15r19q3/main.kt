private var count = 0
private var total = 10

class Bump {
    fun go() {
        count++
        --count
        count--
        total += 1
        println(count++)
        println(++count)
        println(total)
    }
}

class Drop {
    fun go() {
        count += 3
        ++count
        println(count)
    }
}

fun main() {
    Bump().go()
    Drop().go()
    count++
    --count
    println(count--)
    println(--count)
    println(count)
}
