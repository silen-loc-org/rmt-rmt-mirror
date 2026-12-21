fun hanoi(n: Int, from: Char, to: Char, via: Char, moves: MutableList<String>) {
    if (n == 0) return
    hanoi(n - 1, from, via, to, moves)
    moves.add("$from->$to")
    hanoi(n - 1, via, to, from, moves)
}

fun permutations(items: List<Char>): List<String> {
    if (items.size <= 1) return listOf(items.joinToString(""))
    val result = mutableListOf<String>()
    for (i in items.indices) {
        val rest = items.filterIndexed { idx, _ -> idx != i }
        for (p in permutations(rest)) {
            result.add(items[i] + p)
        }
    }
    return result
}

val memo = HashMap<Int, Long>()

fun fib(n: Int): Long {
    if (n < 2) return n.toLong()
    return memo.getOrPut(n) { fib(n - 1) + fib(n - 2) }
}

fun floodFill(grid: Array<CharArray>, r: Int, c: Int, target: Char, repl: Char): Int {
    if (r < 0 || c < 0 || r >= grid.size || c >= grid[0].size) return 0
    if (grid[r][c] != target) return 0
    grid[r][c] = repl
    return 1 + floodFill(grid, r + 1, c, target, repl) +
        floodFill(grid, r - 1, c, target, repl) +
        floodFill(grid, r, c + 1, target, repl) +
        floodFill(grid, r, c - 1, target, repl)
}

fun gcd(a: Int, b: Int): Int = if (b == 0) a else gcd(b, a % b)

fun power(base: Long, exp: Int): Long {
    if (exp == 0) return 1L
    val half = power(base, exp / 2)
    return if (exp % 2 == 0) half * half else half * half * base
}

fun digitsSum(n: Int): Int = if (n < 10) n else n % 10 + digitsSum(n / 10)

fun main() {
    val moves = mutableListOf<String>()
    hanoi(3, 'A', 'C', 'B', moves)
    println("${moves.size} moves: ${moves.joinToString(" ")}")
    println(permutations(listOf('a', 'b', 'c')))
    println(fib(40))
    println(memo.size)
    val grid = arrayOf(
        "..##".toCharArray(),
        ".#..".toCharArray(),
        "##.#".toCharArray()
    )
    println("filled=" + floodFill(grid, 0, 0, '.', 'o'))
    for (row in grid) println(String(row))
    println(gcd(84, 36))
    println(power(3, 13))
    println(digitsSum(98765))
}
