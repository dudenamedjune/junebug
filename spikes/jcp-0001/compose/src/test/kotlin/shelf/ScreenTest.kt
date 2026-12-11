package shelf

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runComposeUiTest
import kotlin.test.Test

class ScreenTest {
    @OptIn(ExperimentalTestApi::class)
    @Test
    fun joinShowsErrorsThenConfirmation() = runComposeUiTest {
        var state = startJoin()
        setContent { NodeView(viewJoin(state), onTyping = { _, _ -> }, onSwitching = { _, _ -> }, onPressing = {}) }
        onNodeWithText("join the shelf").assertIsDisplayed()
        state = updateJoin(state, "submitting")
        setContent { NodeView(viewJoin(state), onTyping = { _, _ -> }, onSwitching = { _, _ -> }, onPressing = {}) }
        onNodeWithText("name is required").assertIsDisplayed()
        onNodeWithText("email needs an @ and a dot").assertIsDisplayed()
        state = updateJoin(state, "typing", field = "name", value = "ada")
        state = updateJoin(state, "typing", field = "email", value = "ada@shelf.test")
        state = updateJoin(state, "switching", field = "news", flag = true)
        setContent { NodeView(viewJoin(state), onTyping = { _, _ -> }, onSwitching = { _, _ -> }, onPressing = {}) }
        onNodeWithText("you are on the list").assertIsDisplayed()
        onNodeWithText("we will write to you").assertIsDisplayed()
    }

    @OptIn(ExperimentalTestApi::class)
    @Test
    fun searchFilters() = runComposeUiTest {
        val state = Search("river", "")
        setContent { NodeView(viewSearch(state), onTyping = { _, _ -> }, onSwitching = { _, _ -> }, onPressing = {}) }
        onNodeWithText("the river").assertIsDisplayed()
        onNodeWithText("1 book").assertIsDisplayed()
    }

    @OptIn(ExperimentalTestApi::class)
    @Test
    fun detailFailureThenRetry() = runComposeUiTest {
        var state = startDetail("missing").copy(status = "failed", error = "not found")
        setContent {
            NodeView(viewDetail(state), onTyping = { _, _ -> }, onSwitching = { _, _ -> }, onPressing = { state = startDetail("river") })
        }
        onNodeWithText("not found").assertIsDisplayed()
        onNodeWithText("retry").performClick()
        setContent { NodeView(viewDetail(startDetail("river")), onTyping = { _, _ -> }, onSwitching = { _, _ -> }, onPressing = {}) }
        onNodeWithText("loading the book").assertIsDisplayed()
    }
}
