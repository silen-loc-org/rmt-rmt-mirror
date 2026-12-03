import java.io.PrintStream

fun report(out: PrintStream, next: (String) -> String, shouldReport: (String) -> Boolean): (String) -> String = {
    try {
        next(it).let { response ->
            out.println(
                listOfNotNull(
                    "***** RESPONSE $response *****",
                    response.trim().takeIf { shouldReport(response) }
                ).joinToString("\n")
            )
            response
        }
    } catch (e: Exception) {
        out.println("failed")
        throw e
    }
}

fun main() {
    println(report(System.out, { it }, { true })("a"))
}
